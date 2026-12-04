//! `RepoConfig` with no key: every allow-listed repository-local setting in
//! one read of the repository's own config file (`config_entries`), instead
//! of one read per key (a process each on the system backend: ten with the
//! file system monitor and untracked cache rows).

use std::collections::BTreeMap;

use gitpoulpi_core::domain::RepoRef;
use gitpoulpi_core::repo_config::REPO_CONFIG_KEYS;
use gitpoulpi_core::{GitBackend, Result};

/// `{key: value | null}` for every key of [`REPO_CONFIG_KEYS`], keys spelled
/// as the list spells them. Same answer as `repo_config` per key: the last
/// value when a key is repeated, trimmed, an empty one is unset.
pub fn read(backend: &dyn GitBackend, repo: &RepoRef) -> Result<BTreeMap<String, Option<String>>> {
    let mut sections: Vec<String> = REPO_CONFIG_KEYS
        .iter()
        .filter_map(|(k, _)| Some(format!("{}.", k.split_once('.')?.0)))
        .collect();
    sections.sort();
    sections.dedup();
    let prefixes: Vec<&str> = sections.iter().map(String::as_str).collect();
    let entries = backend.config_entries(repo, &prefixes)?;
    Ok(collect(&entries))
}

fn collect(entries: &[(String, String)]) -> BTreeMap<String, Option<String>> {
    REPO_CONFIG_KEYS
        .iter()
        .map(|(key, _)| {
            let value = entries
                .iter()
                .rev()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v.trim().to_string())
                .filter(|v| !v.is_empty());
            ((*key).to_string(), value)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_answered_last_value_first_and_case_blind() {
        let entries = vec![
            ("core.autocrlf".to_string(), "true".to_string()),
            ("core.autocrlf".to_string(), "input".to_string()),
            ("core.fsmonitor".to_string(), "true".to_string()),
            ("core.untrackedcache".to_string(), " ".to_string()),
            ("user.name".to_string(), "Ada".to_string()),
        ];
        let all = collect(&entries);
        assert_eq!(all.len(), REPO_CONFIG_KEYS.len());
        assert_eq!(all["core.autocrlf"].as_deref(), Some("input"));
        assert_eq!(all["core.fsmonitor"].as_deref(), Some("true"));
        assert_eq!(all["core.untrackedCache"], None);
        assert_eq!(all["user.name"].as_deref(), Some("Ada"));
        assert_eq!(all["core.eol"], None);
    }

    /// Both backends answer the one-read form exactly as the key-by-key one.
    #[test]
    fn the_one_read_matches_the_key_by_key_reads() {
        let repo = gitpoulpi_testkit::TestRepoBuilder::new()
            .commit("c1")
            .config("core.autocrlf", "input")
            .config("core.untrackedCache", "true")
            .config("commit.gpgSign", "false")
            .config("user.name", "Ada Lovelace")
            .build();
        let r = repo.repo_ref();
        let backends: Vec<Box<dyn GitBackend>> = vec![
            Box::new(gitpoulpi_cli_backend::SystemGitBackend::new()),
            Box::new(gitpoulpi_git2_backend::Git2Backend::new()),
        ];
        for backend in backends {
            let all = read(backend.as_ref(), &r).unwrap();
            for (key, _) in REPO_CONFIG_KEYS {
                assert_eq!(
                    all[*key],
                    backend.repo_config(&r, key).unwrap(),
                    "{} {key}",
                    backend.name()
                );
            }
            assert_eq!(all["core.untrackedCache"].as_deref(), Some("true"));
        }
    }
}
