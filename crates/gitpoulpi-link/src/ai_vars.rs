//! The words of the prompt variables (`${repo}`, `${uilang}`...) in the
//! instruction editor, in the interface language. The names, examples and the
//! expansion live in `gitpoulpi_ai::vars`; the completion model too.

use gitpoulpi_ai::vars::VARIABLES;
use gitpoulpi_i18n::msg::ai_page as msg;

/// The sentence describing variable `name`.
pub fn description(name: &str) -> &'static str {
    match name {
        "uilang" => msg::VAR_UILANG,
        "repo" => msg::VAR_REPO,
        "branch" => msg::VAR_BRANCH,
        "ref" => msg::VAR_REF,
        "commit" => msg::VAR_COMMIT,
        "commit_subject" => msg::VAR_COMMIT_SUBJECT,
        "date" => msg::VAR_DATE,
        "time" => msg::VAR_TIME,
        "datetime" => msg::VAR_DATETIME,
        "user" => msg::VAR_USER,
        "email" => msg::VAR_EMAIL,
        "remote" => msg::VAR_REMOTE,
        "host" => msg::VAR_HOST,
        "files" => msg::VAR_FILES,
        _ => msg::VAR_ACTION,
    }
    .get()
}

/// "description (e.g. example)" for variable `name`.
pub fn hint(name: &str) -> String {
    let example = VARIABLES
        .iter()
        .find(|v| v.name == name)
        .map_or("", |v| v.example);
    msg::variable_hint(description(name), example)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variable_has_its_own_sentence_and_a_hint_with_its_example() {
        for v in VARIABLES {
            assert!(!description(v.name).is_empty(), "{}", v.name);
            assert!(hint(v.name).contains(v.example), "{}", v.name);
        }
        assert_eq!(hint("repo"), "Repository folder name (e.g. gitpoulpi)");
    }
}
