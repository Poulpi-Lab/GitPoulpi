//! The commit details pane against the terminal UI's, second pass: the `LFS only` box of the filter row, the
//! multi-selection of the commit's files with its menus, the "which file?" picker, the Edit image
//! `Configure...` row, the empty-area menus and the issue tokens of the message. Real gestures.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

fn plain_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("src/a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let root = repo.root();
    std::fs::write(root.join("src/a.txt"), "a\nmore\n").unwrap();
    std::fs::write(root.join("b.txt"), "b\n").unwrap();
    std::fs::write(root.join("c.txt"), "c\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "three files, see #123"]);
    repo
}

fn on(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    rev: &str,
    files: usize,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let (window, ws) = open_log(cx, repo, 3);
    select(cx, &ws, oid(repo, rev));
    wait_until(cx, "the files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).shows_commit() && ws.right.read(cx).commit_file_paths().len() == files
        })
    });
    settle(cx, window);
    (window, ws)
}

fn listed(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
    ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_row_paths())
}

#[gpui_kit::test]
fn the_lfs_only_box_sits_at_the_end_of_the_filter_row_and_filters_the_commits_files(
    cx: &mut TestAppContext,
) {
    if std::process::Command::new("git")
        .args(["lfs", "version"])
        .output()
        .is_err()
    {
        return;
    }
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .with_lfs_origin()
        .unwrap()
        .with_lfs()
        .unwrap()
        .lfs_track("*.bin")
        .unwrap()
        .commit_lfs_file("big.bin", b"large content", "add big")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("small.txt"), "s\n").unwrap();
    std::fs::write(repo.root().join("big.bin"), "larger content than before").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "touch both"]);
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid(&repo, "HEAD"));
    wait_until(cx, "the LFS state and the files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.lfs_view().is_some_and(|v| v.is_lfs("big.bin"))
                && ws.right.read(cx).commit_file_paths().len() == 2
        })
    });
    settle(cx, window);
    assert!(
        drawn(cx, window, "commit-lfs-only"),
        "the box is offered for a repository with LFS files"
    );
    let (filter, lfs) = (
        bounds(cx, window, "detail-filter"),
        bounds(cx, window, "commit-lfs-only"),
    );
    assert!(
        filter.right() <= lfs.left() + gpui_kit::px(1.0),
        "the box is at the row's right end, after the field"
    );
    assert_eq!(listed(cx, &ws).len(), 2);
    let at = centre(cx, window, "commit-lfs-only");
    click_at(cx, window, at, NONE);
    wait_until(cx, "the filter", |cx| {
        ws.read_with(cx, |ws, _| ws.lfs_only())
    });
    assert_eq!(listed(cx, &ws), vec!["big.bin".to_string()]);
    let at = centre(cx, window, "commit-lfs-only");
    click_at(cx, window, at, NONE);
    wait_until(cx, "the filter off", |cx| {
        ws.read_with(cx, |ws, _| !ws.lfs_only())
    });
    assert_eq!(listed(cx, &ws).len(), 2);
}

#[gpui_kit::test]
fn a_message_with_a_resolving_reference_still_draws_its_summary_as_a_marked_up_line(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_config::ApiFamily;
    use gitpoulpi_hosting::refs::{IssueLinker, RefContext};
    let repo = plain_repo();
    let (window, ws) = on(cx, &repo, "HEAD", 3);
    let before = size_of(cx, window, "detail-summary");
    // The linked tracker makes `#123` a link: the message is marked up instead of fenced, the line stays
    // one line with its words.
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.set_ref_context(
                RefContext {
                    issues: Some(IssueLinker {
                        family: ApiFamily::Github,
                        web_base: "https://example.com".into(),
                        project: "orbit/app".into(),
                        project_keys: Vec::new(),
                        cards: Vec::new(),
                    }),
                    pulls: None,
                },
                cx,
            )
        })
    });
    settle(cx, window);
    let after = size_of(cx, window, "detail-summary");
    assert!(
        after.height <= before.height + gpui_kit::px(4.0),
        "the summary keeps its one line: {before:?} then {after:?}"
    );
}

#[gpui_kit::test]
fn a_squash_merge_fills_the_empty_form_with_gits_message(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("base.txt", "b\n", "add base")
        .unwrap()
        .build();
    let main = repo
        .git(&["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();
    repo.git(&["checkout", "-q", "-b", "feature"]);
    std::fs::write(repo.root().join("notes.txt"), "n\n").unwrap();
    repo.git(&["add", "notes.txt"]);
    repo.git(&["commit", "-q", "-m", "feat: add notes\n\nthe body of it"]);
    repo.git(&["checkout", "-q", &main]);
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    settle(cx, window);
    let summary =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx));
    assert_eq!(summary(cx), "", "the form starts empty");
    // `git merge --squash` stages the work and leaves SQUASH_MSG: the form opens with it.
    repo.git(&["merge", "--squash", "feature"]);
    wait_until(cx, "the squash message in the form", |cx| {
        !summary(cx).is_empty()
    });
    assert!(summary(cx).contains("Squashed commit"), "{}", summary(cx));
}
