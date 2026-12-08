//! The review of a request of the window's repository reads its code from git, as the terminal UI's
//! (`ReviewView::open`, `CodeSource::Git`): the request's head and target branch are fetched from the remote
//! into `refs/gitpoulpi/pr/<n>`, the Files page diffs them (in the host's file order) and the Commits page
//! lists the fetched commits; the host is asked for neither the patch nor the commits. Real gestures on the
//! review's page tabs; a fake host and a local bare remote, no socket.

use crate::gesture_common as g;
use crate::review_common;

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;
use review_common::*;

/// `main` with `src/lib.rs`; the request (`topic`, two commits) adds `README.md` (the fake host lists it as
/// modified) and changes `src/lib.rs` with words the host's own patch does not have, and is on the remote as
/// GitLab keeps it (`refs/merge-requests/1/head`).
fn repo_with_request() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("src/lib.rs", "fn a() {}\nfn b() {}\nfn d() {}\n", "lib")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .branch("topic")
        .unwrap()
        .commit_file("README.md", "# Title\nfrom git\n", "readme from git")
        .unwrap()
        .commit_file(
            "src/lib.rs",
            "fn a() {}\nfn b() { 2 }\nfn d() {}\n",
            "lib from git",
        )
        .unwrap()
        .push("topic")
        .unwrap()
        .push("topic:refs/merge-requests/1/head")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build()
}

fn click(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, sel: &str) {
    let at = g::centre(cx, window, sel);
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
}

#[gpui_kit::test]
fn a_repository_review_fetches_the_request_and_shows_its_code_and_commits_from_git(
    cx: &mut TestAppContext,
) {
    let host = Host::new();
    let repo = repo_with_request();
    let (window, ws) = open_with_code(cx, &repo, &host, profile(), true);
    hosting::focus_sections(cx, window, &ws);
    hosting::select_item(cx, &ws, "Add the topic");
    key(cx, window, "enter");
    wait_until(cx, "the review's code", |cx| {
        review(cx, &ws).is_some_and(|v| {
            v.read_with(cx, |v, _| {
                v.loaded()
                    .is_some_and(|l| l.git.is_some() || l.code_err.is_some())
            })
        })
    });
    let v = view(cx, &ws);
    assert_eq!(
        v.read_with(cx, |v, _| v.code_err().map(str::to_string)),
        None
    );
    // The request's refs are in the repository.
    let fetched = repo.git(&["rev-parse", "refs/gitpoulpi/pr/1"]);
    assert_eq!(fetched.trim(), repo.git(&["rev-parse", "topic"]).trim());

    // The Files page: the host's files, in its order, with git's diff of each.
    click(cx, window, "rv-tab-files");
    assert_eq!(v.read_with(cx, |v, _| v.tab()), Tab::Files);
    // The list's rows are the host's: README.md is "modified" there though git added it.
    let skin = g::window_skin(cx);
    assert_eq!(
        g::text_color_of(cx, window, "rv-file-status-1"),
        skin.warning
    );
    let lib = v.read_with(cx, |v, _| {
        let l = v.loaded().unwrap();
        l.diffs
            .iter()
            .map(|d| d.diff.path.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    });
    assert_eq!(lib, vec!["src/lib.rs", "README.md"]);
    let added: Vec<String> = v.read_with(cx, |v, _| {
        v.loaded().unwrap().diffs[0]
            .diff
            .hunks
            .iter()
            .flat_map(|h| h.lines.iter())
            .filter(|l| l.origin == gitpoulpi_core::domain::LineOrigin::Add)
            .map(|l| l.content.trim_end().to_string())
            .collect()
    });
    assert_eq!(
        added,
        vec!["fn b() { 2 }"],
        "git's code, not the host's patch"
    );
    wait_until(cx, "the diff", |cx| {
        v.read_with(cx, |v, cx| v.diff().read(cx).row_count() > 0)
    });
    assert_eq!(host.saw("diff "), 0, "the host's patch is not read");

    // The Commits page: the fetched commits, newest first.
    click(cx, window, "rv-tab-commits");
    assert_eq!(v.read_with(cx, |v, _| v.tab()), Tab::Commits);
    wait_until(cx, "the commit's diff", |cx| {
        v.read_with(cx, |v, _| v.commit_shown().is_some())
    });
    let shas = v.read_with(cx, |v, _| {
        v.commit_list()
            .unwrap()
            .iter()
            .map(|c| (c.sha.clone(), c.summary.clone()))
            .collect::<Vec<_>>()
    });
    let rev = |r: &str| repo.git(&["rev-parse", r]).trim().to_string();
    assert_eq!(
        shas,
        vec![
            (rev("topic"), "lib from git".to_string()),
            (rev("topic~1"), "readme from git".to_string()),
        ]
    );
    assert_eq!(host.saw("commits"), 0, "the host's commit list is not read");
    assert_eq!(host.saw("commit_diff"), 0, "nor a commit's diff");
}
