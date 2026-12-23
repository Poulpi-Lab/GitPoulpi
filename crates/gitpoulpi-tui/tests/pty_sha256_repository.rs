//! Opening a repository whose object ids GitPoulpi cannot read (SHA-256): the Log says so, in the
//! interface language, instead of an empty history, with either backend. Temp config dir and fixture
//! repo only.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::TestRepoBuilder;

const STARTUP: Duration = Duration::from_secs(60);

/// Opens a SHA-256 repository and waits for every one of `words`, short ones: the message wraps.
fn open_and_expect(session: &str, backend: &str, lang: &str, words: &[&str]) {
    let repo = TestRepoBuilder::sha256().commit("the only commit").build();
    let (term, _config) = common::launch(repo.root())
        .session(session)
        .config(format!("[general]\ndefault_backend = \"{backend}\"\n"))
        .env("GITPOULPI_LANG", lang)
        .size(200, 50)
        .start();
    let screen = term
        .wait_for("the refusal in the Log", STARTUP, |s| {
            words.iter().all(|w| s.contains(w))
        })
        .unwrap_or_else(|e| panic!("{backend}: {e}"));
    assert!(!screen.contains("(no commits yet)"), "{}", screen.text());
    assert!(!screen.contains("backend error"), "{}", screen.text());
    let _ = term.stop();
}

#[test]
fn the_log_says_a_sha256_repository_cannot_be_read_with_system_git() {
    let words = ["log error", "SHA-256", "cannot", "fine:"];
    open_and_expect("sha256-system", "system", "en", &words);
}

#[test]
fn the_log_says_it_in_french_with_libgit2() {
    let words = ["erreur du Log", "SHA-256", "identifiants", "intacts"];
    open_and_expect("sha256-git2", "git2", "fr", &words);
}
