//! Headless tests of the look-view intents of an AI agent on the real main window: a diff at a line (hunk or
//! whole file, layout, band), a file at a line, a highlight on what is open, the find bar, the working
//! changes by file, a pull request, a merge conflict; and `ui state` reporting the window's real diff and
//! file. The agent is a second client of the window's embedded daemon (`agent_common`).

use crate::agent_common;
use crate::tabs_common;

use std::path::Path;

use gitpoulpi_core::domain::{Oid, RepoId, UiControl};
use gitpoulpi_ipc::ui::{
    DiffAt, DiffLayout, DiffSide, FileAt, FileMode, HostingItem, HostingView, LineRange, UiIntent,
    UiOutcome, UiState,
};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

use agent_common::*;
use tabs_common::*;

fn text(n: usize, changed: Option<usize>) -> String {
    (1..=n)
        .map(|i| {
            if Some(i) == changed {
                format!("line {i} CHANGED\n")
            } else {
                format!("line {i}\n")
            }
        })
        .collect()
}

fn git_commit(repo: &FixtureRepo, path: &str, contents: &str, message: &str) {
    std::fs::write(repo.root().join(path), contents).unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&[
        "-c",
        "user.name=T",
        "-c",
        "user.email=t@example.org",
        "commit",
        "-q",
        "-m",
        message,
    ]);
}

/// A repository whose last commit changes line 30 of the 60-line `src.txt`.
fn repo_with_edit() -> (FixtureRepo, Oid, Oid) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("src.txt", &text(60, None), "add src")
        .unwrap()
        .build();
    git_commit(&repo, "src.txt", &text(60, Some(30)), "edit src");
    let head = Oid::from_hex(repo.git(&["rev-parse", "HEAD"]).trim()).unwrap();
    let first = Oid::from_hex(repo.git(&["rev-parse", "HEAD~1"]).trim()).unwrap();
    (repo, first, head)
}

fn id(root: &Path) -> RepoId {
    RepoId::from_path(root)
}

fn auto() -> gitpoulpi_ipc::ui::UiOrigin {
    gitpoulpi_ipc::ui::UiOrigin {
        client: "claude-code".into(),
        label: None,
        control: UiControl::Auto,
    }
}

fn ask(cx: &mut TestAppContext, root: &Path, intent: UiIntent) -> UiOutcome {
    show(cx, root, intent, auto())
}

fn ready(cx: &mut TestAppContext, root: &Path, commits: usize) -> Win {
    let w = open_session(cx, root);
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, commits);
    crate::commit_ops_common::remember_all(cx, &ws);
    wait_registered(cx, root);
    w
}

fn diff_of(state: &UiState) -> serde_json::Value {
    state.diff.clone().expect("a diff in the state")
}

fn file_of(state: &UiState) -> serde_json::Value {
    state.file.clone().expect("a file in the state")
}

fn show_diff(path: &str, root: &Path, target: DiffAt, line: Option<u32>) -> UiIntent {
    UiIntent::ShowDiff {
        repo: id(root),
        target,
        path: path.into(),
        line,
        side: DiffSide::New,
        layout: None,
        whole_file: None,
        highlight: None,
    }
}

#[gpui_kit::test]
fn a_diff_is_shown_at_a_line_inside_a_hunk_and_the_state_reports_it(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (repo, _first, head) = repo_with_edit();
    let _w = ready(cx, repo.root(), 3);
    let out = ask(
        cx,
        repo.root(),
        show_diff("src.txt", repo.root(), DiffAt::Commit(head), Some(30)),
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let state = ui_state(cx, repo.root());
    assert_eq!(state.central.as_deref(), Some("diff"));
    let diff = diff_of(&state);
    assert_eq!(diff["target"]["commit"], head.to_hex());
    assert_eq!(diff["path"], "src.txt");
    assert_eq!(diff["cursor_line"], 30);
    assert_eq!(diff["whole_file"], false);
    assert_eq!(diff["highlight"]["lines"], serde_json::json!([30, 30]));
    assert_eq!(diff["highlight"]["side"], "new");
}

#[gpui_kit::test]
fn a_line_outside_every_hunk_widens_to_the_whole_file_once(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (repo, _first, head) = repo_with_edit();
    let _w = ready(cx, repo.root(), 3);
    let out = ask(
        cx,
        repo.root(),
        show_diff("src.txt", repo.root(), DiffAt::Commit(head), Some(5)),
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let diff = diff_of(&ui_state(cx, repo.root()));
    assert_eq!(diff["whole_file"], true, "{diff}");
    assert_eq!(diff["cursor_line"], 5, "{diff}");

    // Asked to stay on the hunks, the same line is a Partial that says why.
    let mut intent = show_diff("src.txt", repo.root(), DiffAt::Commit(head), Some(5));
    if let UiIntent::ShowDiff { whole_file, .. } = &mut intent {
        *whole_file = Some(false);
    }
    let out = ask(cx, repo.root(), intent);
    assert!(
        matches!(&out, UiOutcome::Partial { note, .. } if note.contains("not in a hunk")),
        "{out:?}"
    );

    // A line the file does not have, on the new side: a Partial as well.
    let out = ask(
        cx,
        repo.root(),
        show_diff("src.txt", repo.root(), DiffAt::Commit(head), Some(999)),
    );
    assert!(
        matches!(&out, UiOutcome::Partial { note, .. } if note.contains("999")),
        "{out:?}"
    );
}

#[gpui_kit::test]
fn the_layout_and_band_of_a_diff_are_this_views_and_a_file_the_commit_did_not_touch_is_not_found(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (repo, _first, head) = repo_with_edit();
    let _w = ready(cx, repo.root(), 3);
    let out = ask(
        cx,
        repo.root(),
        UiIntent::ShowDiff {
            repo: id(repo.root()),
            target: DiffAt::Commit(head),
            path: "src.txt".into(),
            line: None,
            side: DiffSide::New,
            layout: Some(DiffLayout::Split),
            whole_file: None,
            highlight: Some(LineRange {
                start_line: 29,
                end_line: 31,
                start_col: None,
                end_col: None,
            }),
        },
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let diff = diff_of(&ui_state(cx, repo.root()));
    assert_eq!(diff["layout"], "split");
    assert_eq!(diff["highlight"]["lines"], serde_json::json!([29, 31]));
    assert_eq!(diff["cursor_line"], 29);

    let out = ask(
        cx,
        repo.root(),
        show_diff("README.md", repo.root(), DiffAt::Commit(head), None),
    );
    assert!(matches!(out, UiOutcome::NotFound { .. }), "{out:?}");
}

#[gpui_kit::test]
fn a_highlight_tints_the_open_diff_and_without_a_text_view_it_is_refused(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (repo, _first, head) = repo_with_edit();
    let _w = ready(cx, repo.root(), 3);
    let range = |a, b| LineRange {
        start_line: a,
        end_line: b,
        start_col: None,
        end_col: None,
    };
    let out = ask(
        cx,
        repo.root(),
        UiIntent::Highlight {
            range: range(3, 4),
            scroll: true,
        },
    );
    assert!(
        matches!(&out, UiOutcome::Refused { reason } if reason.contains("no_text_view")),
        "{out:?}"
    );

    let out = ask(
        cx,
        repo.root(),
        show_diff("src.txt", repo.root(), DiffAt::Commit(head), Some(30)),
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    // On a line inside the hunk, without moving the cursor.
    let out = ask(
        cx,
        repo.root(),
        UiIntent::Highlight {
            range: range(31, 32),
            scroll: false,
        },
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let diff = diff_of(&ui_state(cx, repo.root()));
    assert_eq!(diff["highlight"]["lines"], serde_json::json!([31, 32]));
    assert_eq!(diff["cursor_line"], 30);
    // Scrolling to a line outside the hunks widens the diff to the whole file.
    let out = ask(
        cx,
        repo.root(),
        UiIntent::Highlight {
            range: range(8, 9),
            scroll: true,
        },
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let diff = diff_of(&ui_state(cx, repo.root()));
    assert_eq!(diff["cursor_line"], 8, "{diff}");
    assert_eq!(diff["whole_file"], true);
}

#[gpui_kit::test]
fn a_file_is_shown_at_a_line_with_a_tint_and_a_line_past_the_end_is_a_partial(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (repo, _first, head) = repo_with_edit();
    let _w = ready(cx, repo.root(), 3);
    let file = |line, highlight, column| UiIntent::ShowFile {
        repo: id(repo.root()),
        path: "src.txt".into(),
        at: FileAt::Rev(head),
        mode: FileMode::Content,
        line,
        column,
        highlight,
    };
    let out = ask(
        cx,
        repo.root(),
        file(
            Some(40),
            Some(LineRange {
                start_line: 40,
                end_line: 42,
                start_col: None,
                end_col: None,
            }),
            None,
        ),
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let state = ui_state(cx, repo.root());
    assert_eq!(state.central.as_deref(), Some("file"));
    let file_state = file_of(&state);
    assert_eq!(file_state["mode"], "content");
    assert_eq!(file_state["path"], "src.txt");
    assert_eq!(file_state["at"]["rev"], head.to_hex());
    assert_eq!(file_state["selected_line"], 40);
    assert_eq!(file_state["highlight"], serde_json::json!([40, 42]));

    // The highlight intent moves the tint and the cursor.
    let out = ask(
        cx,
        repo.root(),
        UiIntent::Highlight {
            range: LineRange {
                start_line: 10,
                end_line: 11,
                start_col: None,
                end_col: None,
            },
            scroll: true,
        },
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let file_state = file_of(&ui_state(cx, repo.root()));
    assert_eq!(file_state["selected_line"], 10);
    assert_eq!(file_state["highlight"], serde_json::json!([10, 11]));

    // Past the end: the last line, and a note saying so. A column cannot be placed here.
    let out = ask(cx, repo.root(), file(Some(500), None, Some(3)));
    assert!(
        matches!(&out, UiOutcome::Partial { note, .. } if note.contains("500")),
        "{out:?}"
    );
    assert_eq!(
        file_of(&ui_state(cx, repo.root()))["selected_line"],
        60,
        "the last line"
    );
    let out = ask(cx, repo.root(), file(Some(5), None, Some(3)));
    assert!(
        matches!(&out, UiOutcome::Partial { note, .. } if note.contains("column")),
        "{out:?}"
    );
}

#[gpui_kit::test]
fn blame_and_history_open_with_the_view_reported(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (repo, first, head) = repo_with_edit();
    let _w = ready(cx, repo.root(), 3);
    let out = ask(
        cx,
        repo.root(),
        UiIntent::ShowFile {
            repo: id(repo.root()),
            path: "src.txt".into(),
            at: FileAt::Rev(head),
            mode: FileMode::Blame,
            line: Some(30),
            column: None,
            highlight: None,
        },
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let file_state = file_of(&ui_state(cx, repo.root()));
    assert_eq!(file_state["mode"], "blame");
    assert_eq!(file_state["selected_line"], 30);

    let out = ask(
        cx,
        repo.root(),
        UiIntent::ShowFile {
            repo: id(repo.root()),
            path: "src.txt".into(),
            at: FileAt::Rev(first),
            mode: FileMode::History,
            line: None,
            column: None,
            highlight: None,
        },
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let file_state = file_of(&ui_state(cx, repo.root()));
    assert_eq!(file_state["mode"], "history");
    assert_eq!(file_state["path"], "src.txt");
}

#[gpui_kit::test]
fn the_working_changes_are_shown_by_file_and_a_diff_of_them_opens_at_a_line(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (repo, _first, _head) = repo_with_edit();
    let w = ready(cx, repo.root(), 3);
    std::fs::write(repo.root().join("src.txt"), text(60, Some(45))).unwrap();
    let ws = w.ws(cx, 0);
    wait_until(cx, "the working-changes row", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).has_wip_row())
    });

    let out = ask(
        cx,
        repo.root(),
        UiIntent::ShowWip {
            repo: id(repo.root()),
            path: Some("nothing.txt".into()),
            staged: false,
            composer: false,
        },
    );
    assert!(matches!(out, UiOutcome::NotFound { .. }), "{out:?}");
    let out = ask(
        cx,
        repo.root(),
        UiIntent::ShowWip {
            repo: id(repo.root()),
            path: Some("src.txt".into()),
            staged: false,
            composer: true,
        },
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let current = ws.read_with(cx, |ws, cx| ws.right.read(cx).current_file());
    assert_eq!(
        current.map(|(p, _)| p),
        Some("src.txt".to_string()),
        "the file is selected in the Status pane"
    );

    let out = ask(
        cx,
        repo.root(),
        show_diff("src.txt", repo.root(), DiffAt::Unstaged, Some(45)),
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let diff = diff_of(&ui_state(cx, repo.root()));
    assert_eq!(diff["target"], "unstaged");
    assert_eq!(diff["cursor_line"], 45);

    // The staged half has nothing for this file.
    let out = ask(
        cx,
        repo.root(),
        show_diff("src.txt", repo.root(), DiffAt::Staged, Some(1)),
    );
    assert!(matches!(out, UiOutcome::NotFound { .. }), "{out:?}");
}

#[gpui_kit::test]
fn the_find_bar_opens_with_the_query_and_a_pull_request_without_a_host_is_refused(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (repo, _first, head) = repo_with_edit();
    let w = ready(cx, repo.root(), 3);
    let out = ask(
        cx,
        repo.root(),
        UiIntent::ShowSearch {
            repo: id(repo.root()),
            query: "add src".into(),
        },
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let ws = w.ws(cx, 0);
    let (query, selected) = ws.read_with(cx, |ws, cx| {
        let log = ws.log.read(cx);
        (log.search_query().to_string(), log.selected_commit())
    });
    assert_eq!(query, "add src");
    assert_ne!(selected, Some(head), "the first hit is selected");

    let out = ask(
        cx,
        repo.root(),
        UiIntent::ShowHosting {
            repo: id(repo.root()),
            item: HostingItem::Pr(7),
            view: HostingView::Details,
        },
    );
    assert!(matches!(out, UiOutcome::Refused { .. }), "{out:?}");
}

#[gpui_kit::test]
fn a_conflict_opens_the_merge_view_and_a_file_that_is_not_conflicted_is_not_found(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let base = "a\nb\nc\nd\ne\nf\ng\n";
    let variant = |tag: &str| {
        base.replace("b\n", &format!("b_{tag}\n"))
            .replace("f\n", &format!("f_{tag}\n"))
    };
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("app.rs", base, "add app")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(&repo, "app.rs", &variant("side"), "side edits app");
    repo.git(&["checkout", "-q", &main]);
    git_commit(&repo, "app.rs", &variant("main"), "main edits app");
    assert!(repo.try_git(&["merge", "side"]).is_none());

    let w = ready(cx, repo.root(), 4);
    let ws = w.ws(cx, 0);
    wait_until(cx, "the stopped merge", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).conflict_count() == 1)
    });
    let out = ask(
        cx,
        repo.root(),
        UiIntent::ShowConflict {
            repo: id(repo.root()),
            path: "nothing.rs".into(),
            conflict: None,
        },
    );
    assert!(matches!(out, UiOutcome::NotFound { .. }), "{out:?}");

    let out = ask(
        cx,
        repo.root(),
        UiIntent::ShowConflict {
            repo: id(repo.root()),
            path: "app.rs".into(),
            conflict: Some(2),
        },
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    let state = ui_state(cx, repo.root());
    assert_eq!(state.central.as_deref(), Some("merge"));
    let merge = state.merge.expect("the merge state");
    assert_eq!(merge["path"], "app.rs");
    assert_eq!(merge["conflicts"], 2);
    assert_eq!(merge["conflict"], 2, "{merge}");
}
