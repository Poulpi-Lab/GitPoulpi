//! The Script rule's check and test, frontend-neutral: what the live check
//! line says ([`CheckView`], read from the last [`CheckOutcome`] by
//! [`check_view`]), the key that ties an answer to the script text
//! ([`key_of`]), the lines the check names ([`problem_lines`]), the table a
//! test produces ([`result_lines`]), the reason a test cannot start
//! ([`test_blocker`]) and the scripts the user typed in this window
//! ([`vouched_hashes`]).
//!
//! Plain data and pure functions: the terminal view keeps the debounce, the
//! requests in flight and the painting.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use gitpoulpi_core::domain::rewrite::script::{ScriptCheck, ScriptTestRow};
use gitpoulpi_core::domain::rewrite::{
    script_hash, RewriteField, Rule, RuleKind, ScriptRef, ScriptSource, ScriptTrust,
};
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_i18n::M;

/// What the live check last learned.
pub enum CheckOutcome {
    Done(Box<ScriptCheck>),
    Failed(String),
}

/// Identifies the text of a script (not its parameters): the check's answer
/// is only shown while this still matches.
pub fn key_of(script: &ScriptRef) -> u64 {
    let mut h = DefaultHasher::new();
    std::mem::discriminant(&script.language).hash(&mut h);
    match &script.source {
        ScriptSource::Inline { text } => (0u8, text).hash(&mut h),
        ScriptSource::File { path } => (1u8, path).hash(&mut h),
    }
    h.finish()
}

/// What the check line says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckView {
    /// The build has no scripts.
    NotBuilt,
    /// Nothing typed yet.
    Empty,
    Checking,
    /// Compiles; the entry point found.
    Ok(String),
    /// Compiles but defines no `rewrite_commit`.
    NoFunction,
    /// An external script that nobody trusted yet (it was not started).
    Untrusted,
    /// An external script that answered the dry handshake.
    ExternalOk,
    /// `script:LINE: ...` problems.
    Problems(Vec<String>),
    Failed(String),
}

/// The check line for the script whose key is `key`, from the latest answer
/// `(key it is about, outcome)`. `built`: this build has the script runtime.
pub fn check_view(
    built: bool,
    answer: Option<&(u64, CheckOutcome)>,
    key: Option<u64>,
    empty: bool,
    external: bool,
) -> CheckView {
    if !built {
        return CheckView::NotBuilt;
    }
    if empty {
        return CheckView::Empty;
    }
    match (answer, key) {
        (Some((k, outcome)), Some(key)) if *k == key => match outcome {
            CheckOutcome::Failed(why) => CheckView::Failed(why.clone()),
            CheckOutcome::Done(check) if !check.problems.is_empty() => {
                CheckView::Problems(check.problems.clone())
            }
            CheckOutcome::Done(check) if external => match check.trust {
                ScriptTrust::Untrusted => CheckView::Untrusted,
                _ => CheckView::ExternalOk,
            },
            CheckOutcome::Done(check) => {
                match check
                    .functions
                    .iter()
                    .find(|f| f.as_str() == "rewrite_commit")
                {
                    Some(f) => CheckView::Ok(f.clone()),
                    None => CheckView::NoFunction,
                }
            }
        },
        _ => CheckView::Checking,
    }
}

/// The line numbers a list of `script:LINE: message` problems is about.
pub fn problem_lines(problems: &[String]) -> HashSet<usize> {
    problems
        .iter()
        .filter_map(|p| {
            // `syntax error: script:3: ...` or `script:3: ...`.
            let rest = &p[p.find("script:")? + "script:".len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .collect()
}

/// The name of a commit field in the UI language.
pub fn field_label(field: &RewriteField) -> M {
    match field {
        RewriteField::AuthorName => t::FLD_AUTHOR_NAME,
        RewriteField::AuthorEmail => t::FLD_AUTHOR_EMAIL,
        RewriteField::AuthorDate => t::FLD_AUTHOR_DATE,
        RewriteField::CommitterName => t::FLD_COMMITTER_NAME,
        RewriteField::CommitterEmail => t::FLD_COMMITTER_EMAIL,
        RewriteField::CommitterDate => t::FLD_COMMITTER_DATE,
        RewriteField::Message => t::FLD_MESSAGE,
        RewriteField::Tree => t::FLD_TREE,
        RewriteField::Signature => t::FLD_SIGNATURE,
        RewriteField::Encoding => t::FLD_ENCODING,
    }
}

/// One line of the result table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultLine {
    /// The short id, on the first line of each commit.
    pub commit: Option<String>,
    pub text: String,
    pub kind: ResultKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultKind {
    Change,
    Unchanged,
    Log,
}

/// The table: a line per changed field (`Author name: alex -> ALEX`), the
/// script's `log` lines under their commit, and `no change` for a commit the
/// script left as it was.
pub fn result_lines(rows: &[ScriptTestRow]) -> Vec<ResultLine> {
    let mut out = Vec::new();
    for row in rows {
        let mut first = Some(gitpoulpi_core::domain::short(row.commit));
        for change in &row.fields {
            out.push(ResultLine {
                commit: first.take(),
                text: format!(
                    "{}: {} -> {}",
                    field_label(&change.field).get(),
                    one_line(&change.old),
                    one_line(&change.new)
                ),
                kind: ResultKind::Change,
            });
        }
        if row.fields.is_empty() {
            out.push(ResultLine {
                commit: first.take(),
                text: t::SCRIPT_NO_CHANGE.get().to_string(),
                kind: ResultKind::Unchanged,
            });
        }
        for line in &row.log {
            out.push(ResultLine {
                commit: first.take(),
                text: t::script_log_line(one_line(line)),
                kind: ResultKind::Log,
            });
        }
    }
    out
}

/// `text` on one line, the end trimmed.
pub fn one_line(text: &str) -> String {
    text.trim_end().replace(['\n', '\r'], " ")
}

/// What decides whether a test can start now.
pub struct TestGate<'a> {
    /// This build has the script runtime.
    pub built: bool,
    /// A test is already running.
    pub running: bool,
    /// The script under the cursor has no text (or path) yet.
    pub blank: bool,
    /// What the check line says now.
    pub check: &'a CheckView,
    /// The header parameters the script needs and the rule does not give.
    pub missing_params: &'a [String],
    /// No commit to run on.
    pub no_commits: bool,
}

/// The reason a test cannot start now, if any.
pub fn test_blocker(gate: &TestGate<'_>) -> Option<String> {
    if !gate.built {
        return Some(t::SCRIPT_NOT_BUILT.get().to_string());
    }
    if gate.running {
        return Some(t::B_BUSY.get().to_string());
    }
    if gate.blank || matches!(gate.check, CheckView::Problems(_) | CheckView::Failed(_)) {
        return Some(t::SCRIPT_TEST_FIX_FIRST.get().to_string());
    }
    if !gate.missing_params.is_empty() {
        return Some(t::script_test_params_first(gate.missing_params.join(", ")));
    }
    if gate.no_commits {
        return Some(t::SCRIPT_TEST_NONE.get().to_string());
    }
    None
}

/// The hashes of the recipe's external inline scripts that were typed in
/// this window (`authored`): sent with the requests, so they run without the
/// trust question. Never a script that only came with a recipe or a file.
pub fn vouched_hashes(rules: &[Rule], authored: &[String]) -> Vec<String> {
    rules
        .iter()
        .filter_map(|rule| match &rule.kind {
            RuleKind::Script(s) if s.language.is_external() => match &s.source {
                ScriptSource::Inline { text } => Some(script_hash(text)),
                ScriptSource::File { .. } => None,
            },
            _ => None,
        })
        .filter(|h| authored.contains(h))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::rewrite::ScriptLanguage;

    fn script(language: ScriptLanguage, text: &str) -> ScriptRef {
        ScriptRef {
            language,
            source: ScriptSource::Inline { text: text.into() },
            params: Default::default(),
        }
    }

    #[test]
    fn problem_lines_are_read_from_the_prefix() {
        let lines = problem_lines(&[
            "script:3: unexpected symbol near 'x'".into(),
            "script:12: '=' expected".into(),
            "header line 2: unknown header key `foo`".into(),
        ]);
        assert_eq!(lines, HashSet::from([3, 12]));
    }

    #[test]
    fn language_is_part_of_the_key_and_params_are_not() {
        let mut a = script(ScriptLanguage::Lua, "x");
        let key = key_of(&a);
        a.params.insert("p".into(), "1".into());
        assert_eq!(key_of(&a), key);
        a.language = ScriptLanguage::Shell;
        assert_ne!(key_of(&a), key);
    }

    #[test]
    fn the_check_line_follows_the_answer_for_the_same_key() {
        let answer = (
            7,
            CheckOutcome::Done(Box::new(ScriptCheck {
                functions: vec!["rewrite_commit".into()],
                ..Default::default()
            })),
        );
        let view = |built, a: Option<&(u64, CheckOutcome)>, key, empty| {
            check_view(built, a, key, empty, false)
        };
        assert_eq!(view(false, None, Some(7), false), CheckView::NotBuilt);
        assert_eq!(view(true, Some(&answer), Some(7), true), CheckView::Empty);
        assert_eq!(
            view(true, Some(&answer), Some(7), false),
            CheckView::Ok("rewrite_commit".into())
        );
        assert_eq!(
            view(true, Some(&answer), Some(8), false),
            CheckView::Checking,
            "an answer about other text is not shown"
        );
    }

    #[test]
    fn a_test_waits_for_what_it_needs_in_order() {
        let ok = CheckView::Ok("rewrite_commit".into());
        let mut gate = TestGate {
            built: true,
            running: false,
            blank: false,
            check: &ok,
            missing_params: &[],
            no_commits: false,
        };
        assert_eq!(test_blocker(&gate), None);
        gate.no_commits = true;
        assert_eq!(
            test_blocker(&gate).as_deref(),
            Some(t::SCRIPT_TEST_NONE.get())
        );
        let missing = ["who".to_string()];
        gate.missing_params = &missing;
        assert_eq!(
            test_blocker(&gate),
            Some(t::script_test_params_first("who"))
        );
        gate.blank = true;
        assert_eq!(
            test_blocker(&gate).as_deref(),
            Some(t::SCRIPT_TEST_FIX_FIRST.get())
        );
        gate.running = true;
        assert_eq!(test_blocker(&gate).as_deref(), Some(t::B_BUSY.get()));
        gate.built = false;
        assert_eq!(
            test_blocker(&gate).as_deref(),
            Some(t::SCRIPT_NOT_BUILT.get())
        );
    }

    #[test]
    fn only_typed_external_inline_scripts_are_vouched() {
        let typed = "echo typed";
        let came_with_recipe = "echo other";
        let rule = |language, text: &str| Rule::new(RuleKind::Script(script(language, text)));
        let rules = [
            rule(ScriptLanguage::Shell, typed),
            rule(ScriptLanguage::Shell, came_with_recipe),
            rule(ScriptLanguage::Lua, "typed lua"),
        ];
        let authored = vec![script_hash(typed), script_hash("typed lua")];
        assert_eq!(vouched_hashes(&rules, &authored), vec![script_hash(typed)]);
    }
}
