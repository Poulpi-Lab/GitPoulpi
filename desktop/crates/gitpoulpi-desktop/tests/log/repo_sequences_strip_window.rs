//! The repository's own sequences (`.gitpoulpi/sequences.toml`, committed) nobody trusted yet: a strip over
//! the Log says "This repository defines 1 sequence" with Review, Trust and Ignore, as the terminal UI's
//! (`sequence_run::repo_strip`). A click on Trust trusts the file and the strip goes away.
//!
//! The trust watch is process-wide: this file holds one test.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::Modifiers;

const SEQUENCES: &str = r#"
[[sequences]]
id = "repo-sync"
name = "Repo sync"

[[sequences.steps]]
run = "fetch"

[[sequences.steps]]
run = "stage_all"
"#;

#[gpui_kit::test]
fn an_untrusted_repository_sequence_file_raises_the_strip_and_trust_answers_it(
    cx: &mut gpui_kit::TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file(".gitpoulpi/sequences.toml", SEQUENCES, "add sequences")
        .unwrap()
        .build();
    let (window, _ws) = open_log(cx, &repo, 2);
    cx.update(gitpoulpi_desktop::prefs::PrefsStore::check);
    gesture_common::settle(cx, window);

    assert!(
        gesture_common::drawn(cx, window, "repo-sequences"),
        "the notice strip is drawn over the Log"
    );
    assert!(gesture_common::drawn(cx, window, "repo-sequences-review"));
    assert!(gesture_common::drawn(cx, window, "repo-sequences-ignore"));

    let at = gesture_common::centre(cx, window, "repo-sequences-trust");
    gesture_common::click_at(cx, window, at, Modifiers::default());
    gesture_common::settle(cx, window);
    assert!(
        !gesture_common::drawn(cx, window, "repo-sequences"),
        "Trust answers the notice"
    );
    assert_eq!(
        gitpoulpi_desktop::sequence_run::repo::trusted_defs().len(),
        1,
        "the file's sequence is trusted"
    );
}
